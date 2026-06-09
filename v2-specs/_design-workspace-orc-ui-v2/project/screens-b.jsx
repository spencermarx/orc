/* Create + Plan + Build + Leaf + Utility screens */

/* ---------- New goal creation (overlay over Project) ---------- */
function ScNewGoal(){
  const overlay = (
    <div className="scrim">
      <div className="modal" style={{width:600}}>
        <div className="modal-top"><span className="g">+</span> New goal · wrkbelt</div>
        <div className="field">
          <div className="fl">Describe the goal</div>
          <div className="inp tall">Add rate limiting to all public API endpoints. Use Redis for the token bucket.<span className="cur"></span></div>
        </div>
        <div className="field">
          <div className="fl">Bring a plan or a direction <span className="fh">optional — the board adapts to whatever you give it</span></div>
          <div className="inp tall">Paste a full plan for the board to review, sketch a rough direction, or leave blank…</div>
          <div className="modehint">
            <span className="mh-l">Board will</span>
            <span className="seg sm"><b>Draft</b><b>Extend</b><b className="on">Review</b></span>
            <span className="mh-files">⎘ Paste · ↥ .md</span>
          </div>
          <div className="fh" style={{marginTop:7}}>Empty → the board drafts a plan. A direction → it builds on yours. A full plan → it reviews, debates &amp; gives feedback.</div>
        </div>
        <div className="field" style={{borderBottom:'none'}}>
          <div className="fl" style={{justifyContent:'space-between'}}>
            <span>Shape the plan with me</span>
            <span className="toggle"><span className="mono faint" style={{fontSize:10}}>co-plan</span><span className="sw"></span></span>
          </div>
          <div className="fh">On → you join the architecture board's loop before any engineer is dispatched. Off → runs autonomously (YOLO).</div>
        </div>
        <div className="modal-foot" style={{justifyContent:'flex-end',gap:10}}>
          <span className="btn">Cancel</span>
          <span className="btn prim">Create goal →</span>
        </div>
      </div>
    </div>
  );
  return (
    <WFShell active="home" crumbs={[{label:'◆ orc'},{label:'wrkbelt',here:true}]} overlay={overlay}
      dock={<WFDock who="project-orc" collapsed/>}>
      <div className="page" style={{filter:'blur(.4px)',opacity:.6}}>
        <div className="phead"><div><div className="ptitle">wrkbelt</div><div className="psub">~/code/wrkbelt · claude · 3 engineers</div></div><span className="action">+ New goal</span></div>
        <div className="panel"><div className="panel-h">Active &amp; Paused Goals</div><div style={{height:120}}></div></div>
      </div>
    </WFShell>
  );
}

/* ---------- Goal · Plan (the co-planning loop) ---------- */
function ScGoalPlan(){
  const dock = (
    <WFDock who="Captain"
      composer={<WFComposer drive status="Captain presented a plan — you're driving (Send re-spins the board)" btn="Send"/>}>
      <div className="turn live"><span className="role">Board</span>Consensus reached. Proposed plan: Redis token-bucket middleware + config endpoint + tests. 1 decision flagged.</div>
      <div className="turn you"><span className="role">You</span>use a sliding window, not fixed. and add per-key overrides.</div>
      <div className="turn live">re-spinning the board with your feedback…</div>
    </WFDock>
  );
  return (
    <WFShell active="home" crumbs={[{label:'◆ orc'},{label:'wrkbelt'},{label:'rate-limiting',here:true}]} side={{goal:'rate'}} dock={dock}>
      <div className="page">
        <div className="phead">
          <div><div className="ptitle mono">feat/rate-limiting</div><div className="psub">Captain · Planning · board of 5</div></div>
          <span className="mono faint" style={{fontSize:11}}>goal $0.40 · 210k tok</span>
        </div>
        <Rail8 current={1}/>

        <div className="panel">
          <div className="panel-h">Architecture Board <span className="mono faint" style={{fontSize:10}}>Deliberated to consensus · Presented</span></div>
          <div className="roster" style={{padding:11}}>
            <div className="member"><div className="rn">Lead Architect</div><div className="rr">System Design</div></div>
            <div className="member"><div className="rn">Principal Eng ×2</div><div className="rr">Implementation · Redundancy</div></div>
            <div className="member"><div className="rn">Security</div><div className="rr">Auth · Rate Abuse</div></div>
            <div className="member"><div className="rn">Data</div><div className="rr">Redis · Schema</div></div>
            <div className="member add">+ Add or describe a role</div>
          </div>
        </div>

        <div className="panel" style={{flex:1,overflow:'hidden'}}>
          <div className="panel-h">
            <span>Proposed Plan</span>
            <span className="docfiles"><span className="f on">plan.md</span><span className="f">plan.json</span><span className="seg" style={{fontSize:11,marginLeft:6}}><b className="on">Document</b><b>Decisions ·1</b></span></span>
          </div>
          <div style={{padding:'12px 14px',display:'flex',flexDirection:'column',height:'100%',overflow:'hidden'}}>
            <div className="planwrap" style={{flex:1}}>
              <div className="plandoc">
                <h1>Rate limiting for public API endpoints</h1>
                <div className="docmeta"><span>feat/rate-limiting</span><span>·</span><span>round 2</span><span>·</span><span>board of 5</span></div>
                <p>Add Redis-backed rate limiting to every public endpoint, with runtime-configurable limits and per-key overrides. Protect upstreams without changing client contracts.</p>
                <h2>Approach</h2>
                <p>A sliding-window token-bucket limiter as middleware, fronted by Redis for shared state across instances.</p>
                <ul><li>Middleware on all public routes via the router <code>preHandler</code> hook</li><li>Limits read from config; hot-reloaded through a small admin endpoint</li><li>Standard <code>X-RateLimit-*</code> + <code>Retry-After</code> headers on 429</li></ul>
                <h2>Architecture</h2>
                <div className="pre">request → limiter middleware → Redis (token bucket)
   ├─ allow → handler
   └─ deny  → 429 + Retry-After</div>
                <h2>Work breakdown</h2>
                <p className="faint">Decomposed into beads automatically on approval — not edited here.</p>
                <h2>Risks</h2>
                <ul><li>Redis latency on the hot path — local fallback window</li><li>Clock skew across instances for the sliding window</li></ul>
              </div>
              <div className="toc">
                <div className="th">Contents</div>
                <div className="ti">Overview</div><div className="ti">Approach</div><div className="ti">Architecture</div><div className="ti">Work breakdown</div><div className="ti">Risks</div>
                <div className="th" style={{marginTop:10}}>Decisions ·1</div>
                <div className="ti dec"><span className="dot amber"></span>Window strategy</div>
              </div>
            </div>
            <div style={{display:'flex',gap:10,paddingTop:10,borderTop:'1.2px solid var(--stroke)',marginTop:10}}>
              <span className="btn prim">Approve plan →</span>
              <span className="btn">Send feedback (re-spin board)</span>
              <span className="mono faint" style={{fontSize:10,alignSelf:'center'}}>plan.md + plan.json are companions · approve → Orc decomposes into beads</span>
            </div>
          </div>
        </div>
      </div>
    </WFShell>
  );
}

/* ---------- Goal · Build (bead bento) ---------- */
function BeadCard({sc,id,name,status,foot,lines,warm,tag}){
  return (
    <div className={"card"+(warm?' alert':'')}>
      <div className="card-head">
        <div className="t"><span className={"dot "+sc}></span><span className="mono" style={{fontWeight:500}}>{id}</span> <span style={{fontWeight:500}}>{name}</span></div>
        <div className="card-head-st"><span className="mono" style={{fontSize:10,color:'var(--ink2)'}}>{status}</span></div>
      </div>
      <div className="card-body">
        {tag && <div className="tagchip" style={{marginBottom:6}}>{tag}</div>}
        <div className={"term"+(warm?' warm':'')}>{lines}</div>
      </div>
      <div className="card-foot">{foot.map((f,i)=><span key={i}>{f}</span>)}</div>
    </div>
  );
}

function ScGoalBuild(){
  const dock = (
    <WFDock who="Captain"
      composer={<WFComposer status="Captain is live — message will be queued" btn="Queue"/>}>
      <div className="turn live">3 beads building, 1 in review. integrating bd-a1b2 ↔ bd-3e9c.</div>
      <div className="turn you"><span className="role">You · took over</span>prioritise the tests bead</div>
    </WFDock>
  );
  return (
    <WFShell active="home" crumbs={[{label:'◆ orc'},{label:'wrkbelt'},{label:'rate-limiting',here:true}]} side={{goal:'rate'}} dock={dock}>
      <div className="page">
        <div className="phead">
          <div><div className="ptitle mono">feat/rate-limiting</div><div className="psub">Captain · 4 workers · 1 awaiting you</div></div>
          <div style={{display:'flex',alignItems:'center',gap:12}}>
            <span className="seg"><b className="on">Bento</b><b>Graph</b></span>
            <span className="mono faint" style={{fontSize:11}}>goal $4.10 · 1.9M tok</span>
          </div>
        </div>
        <Rail8 current={5}/>
        <div className="bento" style={{flex:1,gridTemplateRows:'1fr 1fr'}}>
          <BeadCard sc="green" id="bd-a1b2" name="limiter-middleware" status="WORKING"
            lines={<><div className="l d">$ pnpm test middleware</div><div className="l c">✓ token bucket refills</div><div className="l c">✓ rejects over limit</div><div className="l">› writing rate headers<span className="cur"></span></div></>}
            foot={["work/rl/bd-a1b2","12m","$1.20"]}/>
          <BeadCard sc="blue" id="bd-3e9c" name="config-endpoint" status="REVIEWING · R2"
            lines={<><div className="l d">reviewer: changes requested</div><div className="l a">! validate negative limits</div><div className="l">› applying feedback<span className="cur"></span></div></>}
            foot={["work/rl/bd-3e9c","20m","$0.90"]}/>
          <BeadCard sc="amber" warm id="bd-c3d4" name="rate-limit-tests" status="QUESTION"
            lines={<><div className="l">need decision to proceed:</div><div className="l a">? mock redis or use a real instance?</div><div className="l d">paused — awaiting you</div></>}
            foot={["work/rl/bd-c3d4","8m","$0.40"]}/>
          <BeadCard sc="blue" id="bd-merge" name="integration" status="RESOLVING" tag="Conflict-resolver"
            lines={<><div className="l d">gathering context: bd-a1b2 ↔ bd-3e9c</div><div className="l a">⚠ both touched routes.ts</div><div className="l">› reconciling middleware order<span className="cur"></span></div></>}
            foot={["work/rl/goal","3m","$0.30"]}/>
        </div>
      </div>
    </WFShell>
  );
}

/* ---------- Goal · Build (dependency graph) ---------- */
function ScGoalGraph(){
  const dock = <WFDock who="Captain" collapsed/>;
  return (
    <WFShell active="home" crumbs={[{label:'◆ orc'},{label:'wrkbelt'},{label:'rate-limiting',here:true}]} side={{goal:'rate'}} dock={dock}>
      <div className="page">
        <div className="phead">
          <div><div className="ptitle mono">feat/rate-limiting</div><div className="psub">Captain · dependency graph · left → right by depth</div></div>
          <span className="seg"><b>Bento</b><b className="on">Graph</b></span>
        </div>
        <Rail8 current={5}/>
        <div className="panel" style={{flex:1,position:'relative',overflow:'hidden'}}>
          <div className="graph">
            <svg width="100%" height="100%" style={{position:'absolute',inset:0}}>
              <path className="gedge" d="M 238 238 C 334 238 334 158 430 158"/>
              <path className="gedge" d="M 238 238 C 334 238 334 318 430 318"/>
              <path className="gedge" d="M 548 158 C 644 158 644 202 740 202"/>
              <path className="gedge" d="M 548 318 C 644 318 644 202 740 202"/>
              <path className="gedge" d="M 548 318 C 644 318 644 342 740 342"/>
            </svg>
            <div className="gnode green" style={{left:120,top:211}}><div className="gid">bd-a1b2</div><div className="gnm">limiter-middleware</div><div className="gst">Working</div></div>
            <div className="gnode blue" style={{left:430,top:131}}><div className="gid">bd-3e9c</div><div className="gnm">config-endpoint</div><div className="gst">Reviewing · R2</div></div>
            <div className="gnode amber" style={{left:430,top:291}}><div className="gid">bd-c3d4</div><div className="gnm">rate-limit-tests</div><div className="gst">Question</div></div>
            <div className="gnode blue" style={{left:740,top:175}}><div className="gid">bd-merge</div><div className="gnm">integration</div><div className="gst">Conflict-resolver</div></div>
            <div className="gnode" style={{left:740,top:315}}><div className="gid">bd-5e21</div><div className="gnm">docs-update</div><div className="gst">Pending</div></div>
            <div className="glegend">
              <span><span className="dot green"></span> Working</span>
              <span><span className="dot blue"></span> Review</span>
              <span><span className="dot amber"></span> Question</span>
              <span><span className="dot red"></span> Blocked</span>
            </div>
          </div>
        </div>
      </div>
    </WFShell>
  );
}

/* ---------- Session (leaf: engineer + reviewer) ---------- */
function ScSession(){
  return (
    <WFShell active="home" crumbs={[{label:'◆ orc'},{label:'wrkbelt'},{label:'rate-limiting'},{label:'bd-c3d4',here:true}]} side={{goal:'rate'}}>
      <div className="leaf">
        <div className="leaf-head">
          <div style={{display:'flex',alignItems:'center',gap:12}}>
            <span className="role">bd-c3d4 · rate-limit-tests</span>
            <span className="leaf-state amber"><span className="dot amber"></span>Awaiting your answer</span>
            <span className="beadnav">
              <span className="beadnav-trig">Related beads <span className="cv">▾</span></span>
              <div className="beadpop">
                <div className="bp-sec">Depends on</div>
                <div className="bp-row"><span className="dot green"></span><span className="bp-id">bd-a1b2</span><span className="bp-nm">limiter-middleware</span><span className="bp-st green">Working</span></div>
                <div className="bp-sec">Current</div>
                <div className="bp-row cur"><span className="dot amber"></span><span className="bp-id">bd-c3d4</span><span className="bp-nm">rate-limit-tests</span><span className="bp-st amber">Question</span></div>
                <div className="bp-sec">Blocks · 2 downstream</div>
                <div className="bp-row"><span className="dot blue"></span><span className="bp-id">bd-merge</span><span className="bp-nm">integration</span><span className="bp-st blue">Resolving</span></div>
                <div className="bp-row"><span className="dot idle"></span><span className="bp-id">bd-5e21</span><span className="bp-nm">docs-update</span><span className="bp-st faint">Pending</span></div>
              </div>
            </span>
          </div>
          <div style={{display:'flex',alignItems:'center',gap:14}}>
            <span className="seg"><b>Engineer</b><b>Reviewer</b><b className="on">Split</b></span>
            <span className="leaf-cost">$0.40 · 90k tok</span>
          </div>
        </div>
        <div className="panes">
          <div className="spine">
            <div className="pane-h"><span className="ph-l"><span className="hnub"></span><span className="who">Engineer</span></span><span className="faint">work/rl/bd-c3d4</span></div>
            <div className="stream">
              <div className="d">$ pnpm test rate-limit</div>
              <div>writing integration tests for refill window…</div>
              <div className="a">? mock redis or use a real instance?</div>
              <div className="d">— signalled question, paused —</div>
              <div className="took"><span className="tag">you · took over</span><div>use a real redis via testcontainers; mock only in unit tests</div></div>
              <div className="c">› resuming with testcontainers<span className="cur" style={{background:'var(--ink2)'}}></span></div>
            </div>
            <WFComposer drive status="Agent is stopped — you're driving" btn="Send"/>
          </div>
          <div className="companion">
            <div className="pane-h"><span className="ph-l"><span className="hnub blue"></span><span className="who">Reviewer</span></span><span className="faint">Round 1</span></div>
            <div className="verdict">Changes requested · 1</div>
            <div className="stream" style={{flex:1}}>
              <div>reviewed test coverage:</div>
              <div className="a">! missing a test for the 429 retry-after header</div>
              <div className="d">prior rounds ▸ (collapsed)</div>
            </div>
            <WFComposer status="Reviewer is live — message will be queued" btn="Queue"/>
          </div>
        </div>
      </div>
    </WFShell>
  );
}

/* ---------- Command palette (⌘K) ---------- */
function PRow({sc,label,path,sel}){
  return (
    <div className={"presult"+(sel?' sel':'')}>
      <span className="pl"><span className={"dot "+sc}></span>{label}</span>
      <span className="pp">{path}</span>
    </div>
  );
}
function ScPalette(){
  const overlay = (
    <div className="scrim">
      <div className="modal">
        <div className="modal-top"><span className="g">›</span> rate<span className="cur"></span></div>
        <div className="pgroup">
          <div className="pglabel">Jump to</div>
          <PRow sc="green" label="rate-limiting" path="wrkbelt/feat" sel/>
          <PRow sc="amber" label="bd-c3d4 · rate-limit-tests" path="wrkbelt/rate-limiting"/>
        </div>
        <div className="pgroup">
          <div className="pglabel">Chat with</div>
          <PRow sc="green" label="captain · rate-limiting" path="opens dock · reach mode"/>
        </div>
        <div className="pgroup">
          <div className="pglabel">Act</div>
          <PRow sc="amber" label="Answer top inbox item" path="QUESTION · bd-c3d4"/>
          <PRow sc="red" label="Stop bd-c3d4" path="engineer"/>
        </div>
        <div className="modal-foot"><span>↑↓ navigate</span><span>↵ jump</span><span>⌘↵ chat</span></div>
      </div>
    </div>
  );
  return (
    <WFShell active="home" crumbs={[{label:'◆ orc'},{label:'wrkbelt',here:true}]} overlay={overlay}
      dock={<WFDock who="project-orc" collapsed/>}>
      <div className="page" style={{opacity:.5}}><div className="phead"><div className="ptitle">wrkbelt</div></div></div>
    </WFShell>
  );
}

/* ---------- Settings · Autonomy ---------- */
function Hook({l,v,empty,nl}){
  return (
    <div className="hook">
      <div className="hook-l">{l}{nl && <span className="hk-nl">natural language</span>}</div>
      <div className={"hook-v"+(empty?' empty':'')}>{v}</div>
    </div>
  );
}
function Gate2({l,val}){
  return (
    <div className="hook">
      <div className="hook-l">{l}</div>
      <div className="hook-gate">
        <span className={"radio"+(val==='ask'?' on':'')}><span className="rd"></span>ask me</span>
        <span className={"radio"+(val==='auto'?' on':'')}><span className="rd"></span>auto</span>
      </div>
    </div>
  );
}
function ScSettings(){
  return (
    <WFShell crumbs={[{label:'◆ orc'},{label:'settings'},{label:'lifecycle',here:true}]}>
      <div className="page">
        <div className="phead"><div><div className="ptitle">Lifecycle</div><div className="psub">per-project config · resolves project → local → root</div></div></div>
        <div className="set-wrap">
          <SettingsNav active="lifecycle"/>
          <div className="set-body" style={{overflow:'hidden'}}>
            <div className="set-scope">
              <span className="ss-l">Configuring</span>
              <span className="ss-pick">wrkbelt <span className="cv">▾</span></span>
              <span className="ss-hint">inherits root defaults except where overridden</span>
            </div>
            <div className="lc-intro" style={{display:'flex',justifyContent:'space-between',alignItems:'baseline',gap:12}}><span>Empty field = sensible default. A slash command, plain prose, or both — your agents interpret it.</span><span className="faint mono" style={{fontSize:10,flex:'none'}}>Autonomy posture (YOLO) → Agent CLI</span></div>

            <div className="lc-phase">Plan</div>
            <Hook nl l="Planning tool" v="/openspec:proposal — API surface changes first"/>
            <Hook nl l="Involve me" v="when the plan touches core domain models"/>
            <Hook l="Architecture board" v="Lead Architect · Principal Eng ×2 · Security · Data — manage roster"/>
            <div className="lc-phase">Decompose</div>
            <Hook nl l="Bead creation" v="Decompose from tasks.md — one bead per task item"/>
            <div className="lc-phase">Dispatch</div>
            <Hook nl l="Assignment brief" v="Include the test command + acceptance criteria"/>
            <Gate2 l="Approve dispatch" val="ask"/>
            <div className="lc-phase">Setup · Build</div>
            <Hook nl l="Worktree setup" v="pnpm install. Copy .env from project root."/>
            <div className="lc-phase">Review</div>
            <Hook nl l="Dev review" v="/ocr:review — type safety & error handling"/>
            <Hook nl empty l="Goal review" v="empty — skips goal review, delivers after dev review"/>
            <Gate2 l="Approve merge" val="auto"/>
            <div className="lc-phase">Deliver</div>
            <Hook nl l="Delivery pipeline" v="Push branch, open PR → main, update Jira ticket"/>
            <Hook nl l="Involve me" v="when the PR targets main or a release branch"/>

            <div className="lc-health">
              <span>Mark stalled after <b>15m</b></span>
              <span>Auto-restart after <b>30m</b></span>
              <span>Max workers <b>3</b></span>
            </div>
          </div>
        </div>
      </div>
    </WFShell>
  );
}

function HarnessPick({sel}){
  const opts=['claude','opencode','codex','gemini'];
  return (<span className="seg hseg">{opts.map(o=><b key={o} className={sel===o?'on':''}>{o}</b>)}</span>);
}
function CliRow({name,harness,inherits}){
  return (
    <div className="clirow">
      <span className="cli-proj">{name}</span>
      <span className="cli-pick">
        <span className={"cli-opt"+(inherits?' on':'')}>inherit <span className="faint">root</span></span>
        <span className="cli-sep"></span>
        <span className={"cli-dd"+(inherits?'':' on')}>{harness} <span className="cv">▾</span></span>
      </span>
    </div>
  );
}
function ScAgentCLI(){
  return (
    <WFShell crumbs={[{label:'◆ orc'},{label:'settings'},{label:'agent cli',here:true}]}>
      <div className="page">
        <div className="phead"><div><div className="ptitle">Agent CLI</div><div className="psub">which harness runs your agents, and how</div></div></div>
        <div className="set-wrap">
          <SettingsNav active="cli"/>
          <div className="set-body" style={{overflow:'hidden'}}>
            <div className="set-scope">
              <span className="ss-l">Configuring</span>
              <span className="ss-pick">Root defaults <span className="cv">▾</span></span>
              <span className="ss-hint">cascades to all projects unless overridden</span>
            </div>
            <div className="lc-phase">Default harness <span className="faint" style={{textTransform:'none',letterSpacing:0,fontWeight:400}}>· root</span></div>
            <HarnessPick sel="claude"/>
            <div className="lc-phase" style={{marginTop:13}}>Per-project override</div>
            <CliRow name="wrkbelt" harness="claude" inherits/>
            <CliRow name="api-gateway" harness="opencode"/>
            <CliRow name="mobile-app" harness="claude" inherits/>
            <CliRow name="docs-site" harness="gemini"/>
            <div className="lc-phase" style={{marginTop:13}}>Autonomy &amp; permissions</div>
            <div className="lc-master">
              <span className="toggle"><span className="sw off"></span></span>
              <div><div className="lm-t">YOLO — full autonomy</div><div className="lm-d">Skips Orc's approval gates and launches agents with the harness's auto-accept flag. The hard safety net still escalates — blocked · max review rounds · unresolved conflict · escalation.</div></div>
            </div>
            <div className="cli-flags">
              <div className="cf"><span className="cfk">claude</span><span className="cfv">--dangerously-skip-permissions</span></div>
              <div className="cf"><span className="cfk">codex</span><span className="cfv">--dangerously-bypass-approvals-and-sandbox</span></div>
              <div className="cf"><span className="cfk">gemini</span><span className="cfv">--yolo</span></div>
              <div className="cf"><span className="cfk">opencode</span><span className="cfv">file-based permissions</span></div>
            </div>
          </div>
        </div>
      </div>
    </WFShell>
  );
}

function SettingsNav({active}){
  const items=[['cli','Agent CLI'],['lifecycle','Lifecycle'],['usage','Usage & cost'],['appearance','Appearance']];
  return (
    <div className="set-nav">
      <div className="mono faint" style={{fontSize:9.5,padding:'4px 9px 6px'}}>SETTINGS</div>
      {items.map(([k,l])=><div key={k} className={"sn"+(active===k?' on':'')}>{l}</div>)}
    </div>
  );
}
function StatCard({lab,num,sub}){return <div className="ustat"><div className="lab">{lab}</div><div className="num">{num}</div><div className="sub">{sub}</div></div>;}
function BudRow({name,spend,cap,pct,amber,note}){return (<div className="budrow"><span className="budname">{name}</span><div className="budmid">{note?<span className="budnote">{note}</span>:<><div className="budmeter"><div className={"budfill"+(amber?' amber':'')} style={{width:pct+'%'}}></div></div><span className="budspend">{spend}</span></>}</div><span className="moneyin sm">{cap?<><span className="mc">$</span>{cap}</>:<span className="faint">set cap</span>}</span></div>);}
function ScUsageCost(){
  return (
    <WFShell crumbs={[{label:'◆ orc'},{label:'settings'},{label:'usage & cost',here:true}]}>
      <div className="page">
        <div className="phead"><div><div className="ptitle">Usage &amp; cost</div><div className="psub">spend governance · metered from agent-CLI telemetry</div></div><span className="seg"><b className="on">$ dollars</b><b>tokens</b></span></div>
        <div className="set-wrap">
          <SettingsNav active="usage"/>
          <div className="set-body" style={{overflow:'hidden'}}>
            <div className="lc-phase">Summary</div>
            <div className="ustats"><StatCard lab="Today" num="$24" sub="1.2M tok · ~$3/h"/><StatCard lab="7 days" num="$168" sub="9.4M tok"/><StatCard lab="30 days" num="$612" sub="38M tok"/></div>
            <div className="lc-phase">Budgets &amp; alerts</div>
            <div className="budset">
              <div className="budset-row"><div><div className="bl-t">Workspace monthly cap</div><div className="bl-d">Agents pause &amp; escalate at 100%</div></div><span className="moneyin"><span className="mc">$</span>800</span></div>
              <div className="budset-row"><div><div className="bl-t">Alert threshold</div><div className="bl-d">% of cap → Inbox notice</div></div><div className="slider"><div className="track"><div className="fill" style={{width:'80%'}}></div><div className="thumb" style={{left:'80%'}}></div></div><span className="sval">80%</span></div></div>
            </div>
            <div className="lc-phase">Per-project caps · spend this month</div>
            <BudRow name="wrkbelt" spend="$320" cap="400" pct={80} amber/>
            <BudRow name="mobile-app" spend="$96" cap="150" pct={64}/>
            <BudRow name="api-gateway" cap="200" note="no telemetry · opencode"/>
            <BudRow name="docs-site" cap="" note="no telemetry · gemini"/>
            <div className="lc-health"><span>Unit <b>dollars</b> (global)</span><span>Metered on <b>claude</b> · opencode/gemini: no telemetry</span></div>
          </div>
        </div>
      </div>
    </WFShell>
  );
}
function Radio({on,children}){return <span className={"radio"+(on?' on':'')}><span className="rd"></span>{children}</span>;}
function ScAppearance(){
  return (
    <WFShell crumbs={[{label:'◆ orc'},{label:'settings'},{label:'appearance',here:true}]}>
      <div className="page">
        <div className="phead"><div><div className="ptitle">Appearance</div><div className="psub">how Orc looks and what it calls things</div></div></div>
        <div className="set-wrap">
          <SettingsNav active="appearance"/>
          <div className="set-body">
            <div className="lc-phase">Theme</div>
            <div className="hook"><div className="hook-l">Color theme</div><div className="hook-gate"><Radio on>Dark</Radio><Radio>Light <span className="faint">· soon</span></Radio></div></div>
            <div className="lc-phase">Labels</div>
            <div className="hook" style={{position:'relative'}}>
              <div className="hook-l" style={{flexDirection:'row',alignItems:'center',gap:7}}>Naming style<span className="infodot">i</span></div>
              <div className="hook-gate"><Radio on>Standard</Radio><Radio>Fantastical</Radio></div>
              <div className="popover">
                <div className="pop-arrow"></div>
                <div className="pop-t">What is Fantastical?</div>
                <div className="pop-b">Swaps Orc's interface words for orc-themed ones. Labels only — your projects, statuses, paths and data never change.</div>
                <div className="labelmap">
                  <div className="lm-head"><span>Standard</span><span>Fantastical</span></div>
                  <div className="lm-row"><span>Hub</span><span>The Hall</span></div>
                  <div className="lm-row"><span>Project</span><span>Territory</span></div>
                  <div className="lm-row"><span>Goal · Captain</span><span>Campaign · Warchief</span></div>
                  <div className="lm-row"><span>Workers</span><span>Warband</span></div>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </WFShell>
  );
}
Object.assign(window,{ScNewGoal,ScGoalPlan,ScGoalBuild,ScGoalGraph,ScSession,ScPalette,ScSettings,ScAgentCLI,ScUsageCost,ScAppearance});

function DemoSideCollapsed(){
  return <WFShell collapsedSide crumbs={[{label:'◆ orc',here:true}]} side={{dest:'hub'}} dock={<HomeDock/>}><HomeBody/></WFShell>;
}
function DemoDockCollapsed(){
  return <WFShell crumbs={[{label:'◆ orc',here:true}]} side={{dest:'hub'}} dock={<WFDock who="root-orc" collapsed/>}><HomeBody/></WFShell>;
}
function DemoBothCollapsed(){
  return <WFShell collapsedSide crumbs={[{label:'◆ orc',here:true}]} side={{dest:'hub'}} dock={<WFDock who="root-orc" collapsed/>}><HomeBody/></WFShell>;
}
Object.assign(window,{DemoSideCollapsed,DemoDockCollapsed,DemoBothCollapsed});
